# Stage editor: objects, painting and textures

*Category: [Modding](Modding)*

Putting objects on a stage, painting faces, the texture browser and what a texture does to a face. Part of the manual of the [stage editor](Stage-editor).

## New objects

The **New object** tool (key 3) puts a new object (a tree, a post, a bale, a sign ...) on the ground.

1. Choose an object in the **Objects window**.
2. Set the turn: the slider (degrees), **R** (below), or **Shift and the wheel**, 15 degrees a notch.
3. Click the ground. The object stands where the click met the face (the face under the click is the ground it stands
   on), turned as set, and is picked.

One undo deletes the object. It is shown in the scene when the course is made again.

**R** turns the object by the mouse as Blender's rotate does: half a degree a pixel; type degrees and the typed number
takes over; **Enter** or a click keeps it, **Escape** or the right button gives back what it was.

### The Objects window

The Objects window lists **the objects of every stage of the game**. It is built like the Textures window and docked
under the view in the same place. The shelf's **Objects** button, the command palette's "Objects window" or the Item
panel's button open and close it; it is shown while the New object tool, or a line of poles, is up.

- **The first time** the tool is up the editor reads the game's stages' tables of objects and the models, a few every
  frame ("Reading the game's stages: 12 of 70", then "Reading the objects' models: 40 of 300"; the grid says "Reading
  the objects..." meanwhile).
- **A cell** is one kind of object: **a small picture of its model**, drawn as the game draws it from the pictures of a
  stage that has it (it may take a few moments for all the pictures to appear), and its name under it. The name is its
  kind, the number of its model's file ([Object files](Object-files)): the game's data has no names for them. A model
  a mod adds shows its title.
- **Filter** narrows the cells by name, group or the stages that have the object.
- **The tabs** choose what is listed:

  | Tab | Lists |
  | --- | --- |
  | **This stage's** (first) | the kinds the stage being edited has |
  | **All** | every kind |
  | **Trees**, **Buildings**, **Vehicles**, **Signs**, **People**, **Animals**, **Others** | the game's objects by group, and the mods' models that name the group |
  | one tab for each other group name | the models a mod puts in a group of its own (`group` in the mod's `assets.toml`, [Adding models and pictures](Adding-models-and-pictures); a mod may also name a game group, in any case, to put its model there) |

  The game does not say what an object is, so the game's objects were sorted by hand, looking at each one. An object
  that is not in that table is in Others.
- **Hovering a cell** says how large the object is drawn ([Its size and stance](#its-size-and-stance)), which group it
  is in, which stages have it, which of the stage's own objects it is, and the stage whose pictures draw it.
- **A right click on a cell** flies the camera to one the stage has, a little way from it, about its size away, looking
  a little down. Each click shows the next one of the kind.

Odd cases:

- An object whose picture the game does not have (object 487 asks for a picture no file holds) is drawn white, as the
  game draws it.
- Only the records of a stage's objects are read for the list, so the game's test stages that are in none of its
  rallies (11 to 16) give theirs too, although some of their courses' faces name points that are not there (objects 33
  and 495 stand only in those stages).
- A stage or a model that cannot be read at all (a course shorter than its counts, a model that is not there) is named
  once in the Messages window when the list is complete, not on every opening.

### Lean and size

While R is on, an axis key chooses what the mouse, a typed number and Shift and the wheel change, as Blender's R and S
with an axis do:

| Key after R | Changes | The mouse | The wheel (with Shift) | A typed number |
| --- | --- | --- | --- | --- |
| **X** or **Z** | the tip about that level axis of the course | half a degree a pixel | 15 degrees a notch | the tip about that axis (below) |
| **Y** | the turn about the upright axis, as R alone | half a degree a pixel | 15 degrees a notch | the turn |
| **S** | the size | a tenth of a sixteenth of the model a pixel | a sixteenth a notch | how many times the model (1.5; 1 is its natural size) |

- The mouse and the wheel are relative: they change the object by that much from what it was when R was pressed. A
  typed number is always the value itself, never a change, whatever the object had before.
- Each axis key starts again from the pose the object had when R was pressed.
- S alone flies the camera back as ever: the camera does not fly while R is on.
- The tool's panel has **Lean (degrees)**, **Lean heading (degrees)** and **Size (sixteenths)** sliders, with "Usual
  size" to go back to the kind's usual size. A new object starts upright at its kind's usual size until they are set.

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

### The preview

While the tool is up and an object is chosen, the object is drawn as a blue ghost on the ground under the mouse, turned as set (the slider, R, Shift and the wheel turn the ghost), so that a click puts it where and as it is seen. The ghost is the model's shape, not its pictures, placed by the rule the race draws an object by: its record's turn, lean, size and shift from its point; so the ghost, the object put in the editor and the object in the race stand in the same place at the same size (the ghost of selected objects being turned too, a stage's own leaning or enlarged ones included).

### Its size and stance

A stage's record of an object gives its size (in sixteenths of the model as it is modelled: the game draws the same model at different sizes, a pipe at 16 in most stages and at 36 in one) and may lean it. An object put stands upright (no lean, whatever the stage it is from does) at the size the game's stages draw its kind at most often (of sizes as common, the one nearest the model's own); a model a mod adds is put at its own size. The size in the cell's tooltip and the tool's line is that size.

### Objects already there

The objects the stage has and those just put are edited like any other part of the course.

**Picking.** With the Move tool a click picks an object where its model is drawn:

- the model as it stands (turned, leant, sized), every face of it whole, the see-through parts of its pictures too, so
  a long object (a row of spectators) is picked anywhere along it;
- a face only from the side the race draws: a row of spectators seen from behind is not there, and a click goes through
  it;
- an object the race turns to the eye (a spectator drawn as one picture) is met turned to the view, as it is seen;
- the nearest of what the click meets wins, an object before the ground behind it;
- an object whose model the editor cannot read is met within a small sphere about its foot.

The object a click would pick is outlined in yellow under the cursor. Alt+click, or "Next face under cursor", picks the
next one under the cursor.

**Changing.** The Item panel shows "*n* object(s) selected" with a **turn** slider (the turn is made when the slider is
let go), -15 and +15 buttons, "Turn with the mouse (R)" and the **Lean**, **Lean heading** and **Size** sliders (each
sets all the selected objects to the value when let go).

| Do | Does |
| --- | --- |
| **G** (the mouse, or a typed distance along a locked axis), or the handle | moves them |
| **Delete** | deletes them |
| **R**, or **Shift and the wheel** | turns the selected objects as they turn the tool's, all to the first one's turn |
| **R then X or Z** | tips each about the course's axis from its own pose |
| **R then S** | gives them all the size shown |

A blue ghost of each shows the change while R is on. Each is one step of undo. A stage's own object that is turned,
leant or sized is deleted and put again at the end of the course: the edit list holds the usual `remove` and `add_face`
entries, the marker carrying the record's turn, lean and size.

### In the race

The race draws an object and hits it as it stands: its test of a car against an object turns the model's points by the record's turn, lean and lean heading and sizes them by its size, as the drawing does (and the reach within which the points are tried grows with the size), so a leant or enlarged object is hit where it is seen.

### Object properties

With the New object tool up and an object chosen in its list, or with an object selected on the course, the Item panel
has an "Object properties" section: what the object's kind does when a car hits it, by name
([Object files](Object-files#what-a-kinds-record-does)).

| Property | Values |
| --- | --- |
| *Hit* | none, solid, shakes, falls, rises, touches, flashes |
| *Reach* | centre: only the place the object stands on is tried against the car; outline: every point of its model |
| *Sound* | 0 to 11 |
| *Drawn to* | the distance in units, 0 for always |

- **One of the game's own objects**: they are only shown, with a note that they belong to the game. The table is the
  game's, one for the whole game, so a stage cannot give an object a record of its own. A model of a mod can take the
  kind's record (`behaves_like`, [Adding models and pictures](Adding-models-and-pictures)) and change what it names.
- **A model a mod adds**, the mod being a folder: they are edited there. Each change is one step of undo (Ctrl+Z,
  Ctrl+Y), the model's entry in the mod's `assets.toml` is written when the edits are saved (Ctrl+S), and the race uses
  the new values the next time the game starts a race after the editor is closed. The mod's `assets.toml` is read and
  written as a table, so comments in it are not kept.
- **A model of a mod in an archive**: its properties are read, not written. Unpack the mod into a folder of mods to
  change them.

### How the stage draws it

 A stage's table of objects has 54 slots (2 to 55); each holds the kind of the objects that stand as that slot,
and the stage's picture lists give the pictures the models name by a texture kind. An object of a kind the stage's table already holds
stands as that slot. An object of another kind **takes a free slot** (one that holds no kind, else one nothing on the course stands
as) and the table is set so; the places of the stage's picture lists the model names by texture kind that the stage leaves empty are given the pictures
of the stage the object is from, and a place the stage has a picture in keeps it (the object is then drawn in the stage's own look: the
message says which). A model that names a texture kind no list gives a picture (a lorry's kind 144 has no place in the lists and no fixed picture; a house's kind 107 has a place the source stage leaves empty) is drawn with the picture of the same number (`TX0144`), so the stage loads that picture as an `[[object_picture]]` entry: the object is drawn textured in the editor, in the thumbnail and in the race. **The limit**: the table has 54 slots; when objects stand as all of them the tool refuses with that reason ("delete
the objects of one kind first"). The models also have to fit the game's room for objects when the stage loads, as every
stage's do.

It is saved in the [edit list](Stage-editor-stages#the-edit-list) as an `[[add_face]]` with a `marker` and, for the table, `[[object_slot]]` (`slot`, `kind`),
`[[object_skin]]` (`texture_kind`, `picture`) and `[[object_picture]]` (`picture`) entries, one step of undo with the object. The stage of a mod saves the same two
tables in its extended course file (`OBJS` and `SKIN`: [Course files](Course-files#the-extended-course-format)).

## Painting and the eyedropper

Two gestures for dressing a stage without selecting faces one by one. Both work in a stage, in a mod's stage and in a mod's mode (the
connected rally's join editor, where the gift is kept as entries of the mode's document, one undo step like any other edit). Holding X or
I opens the **Paint and eyedropper** window (its close button puts both away until the next time X or I is held).

Not while a G grab is going: X, Y and Z then only lock the grab to an axis, and I does nothing. X and I are keys the
editor keeps: mods' commands may not use either.

### The eyedropper (hold I)

1. Hold I and click a face: its whole look is taken, and the window lists it.
2. The eyedropper is now up: a plain click on a face gives it the ticked parts of the look. The button *Give to the
   selected faces* gives it to the selection.
3. Escape (or the window's button) puts the eyedropper down, so that clicks pick again.

The look taken:

- the picture: the texture, with the repeat and mirror its entry holds, and the picture over it with its opacity at the
  four corners;
- how the picture lies: its turn on the face, or picture corners of its own, which a piece the knife or a builder cut
  carries;
- the four corner lights and the switches.

It stays taken until another is, also when the course is built again or saved and loaded: its pictures are found again
in the new table by their kinds.

| Tick | Gives | At first |
| --- | --- | --- |
| *picture* | the taken picture, with its repeat and mirror | ticked |
| *lay* | how the picture is turned | ticked |
| *light* | the light at the corners | ticked |
| *switches* | the switches (solid, driveable, wet) | not ticked, so that a stray click cannot make ground solid |
| *opacity* (only when the taken face has a picture over) | the opacity of the picture over, corner for corner | ticked |

Each gift is one undo step (the picture, lay, switches and the light together). Ctrl+T, the New face tool's "Copy the
picked face's look" and this are one rule: Ctrl+T is the eyedropper's gift with only the picture ticked.

**The picture over.**

- A picture over a face's own stays unless *picture* and *lay* are both given. Then the face gets the taken face's
  picture over, laid as it lies there, or loses its own when the taken face has none, so that it shows what the taken
  face shows (the window says "no picture over it" for such a face).
- *Opacity* gives each corner of a face the taken face's matching corner's (corner 0 that of corner 0, and so on), as
  the light is given. It goes to the faces that have a picture over after the gift (the taken one, or their own when
  the picture is not given) and to no other.
- The picture over is laid in the taken face's corner order, so a corner shows the same corner of that picture on both
  faces and its opacity follows the picture. A fade across a strip (clear by the road, whole at the verge) carries on
  along faces that lie the same way; a face laid the other way round gets it the other way round, as its picture is.
- With the picture and the lay both given, a face's own picture corners become the taken face's, or are deleted when it
  has none, so that the picture is laid by its entry as on the taken face. A game stage's edit list keeps no picture
  corners for the stage's own faces, so such a gift to one of them is refused with the reason.

**In a mod's mode.**

- The lay is given with the picture only.
- The light and the opacity are given as taken: the lights as corner-light entries (for each light, the corners that
  get it), the opacities as corner-opacity entries beside them. They are named by the faces' own centres, so a face is
  found again even when its texture was changed by an entry before.
- A mod's own texture entry (one with a record of its own: a picture laid another way, repeated, mirrored) is given
  with its record, so the faces get the same entry, not the first of the kind.
- Not given: a face's own picture corners (the mode's document has no entry for them: the builder makes them when it
  cuts tiles; the window and the message say so), and the record of the picture over's entry (its entry names the kind
  only).
- The parts of one gift (the picture over, the picture with its lay, the switches, the lights, the opacities) are one
  step of the document: if the mod's program refuses any of them, nothing of the gift is kept and its reason is said.
- A Lighten or Darken stroke is asked of all its faces at once, one step of the document; the faces end up selected.
- The course is rebuilt after each gift by the mod's program, which takes the time any entry of the document takes
  (about a second on a quiet machine).

### Paint mode (hold X)

Hold X and press the left button over the course, then sweep. A ring shows the brush, and the faces it will touch are
lit. Nothing is changed until the button is let go, and then the whole sweep is one undo step. The right button or
Escape gives a stroke up.

**The brush** is a sphere of the chosen radius on the face under the mouse.

- The radius is 1 cm to 100 m on a logarithmic slider (6 m at first), or 0: the face under the mouse alone, however
  small it is.
- The wheel sets it while X is held (the camera stays), Shift and the wheel in finer steps. One notch below 1 cm is the
  face-only brush, and one notch up from it is 1 cm again.

**What a stroke gives** is set in the window:

| Stroke | Gives |
| --- | --- |
| *picture* | the picture chosen in the Textures window (Face's picture, not "Picture over it") |
| *taken look* | the eyedropper's ticked parts. Taking a look with I switches paint to it |
| *lighten*, *darken* | the light step (1 to 64 of 255, 16 at first), in every face that uses the corners of the faces swept, as the Light section does |
| *set light* | every corner of the faces swept is set to the value of the window's Light slider (0 to 255; the same value as the Light section's, shared between them) |

A stroke keeps to faces of the kind it began on (ground, or walls), so a sweep along the foot of a wall paints no wall.
Each face is given the gift once however often the brush passes over it.

## The texture browser

The browser is **a window of its own**: a wide strip of thumbnails, so there is one scroll (the grid's own) and no
wheeling through the Item panel to find a texture. Animated textures move on the stage in the editor
as they do in the race.

- **K** shows and hides it, as do the button in the Item panel's "Textures" section and the shelf's. It is closed the
  first time the editor opens, so the view's lower part is free, and then stays as it was left.
- It is docked at first under the view, between the shelf and the Item panel and above the status bar. It can be moved
  and resized like the other windows and stays where it is put.
- **Its controls are in rows above the grid**: Show, Filter, Size, how many are shown, what a click puts the texture
  on, None, the texture chosen last (with "Use for new faces" and "Show a face with it", which act on it), and the
  buttons "Collections..." and "By number or file..." that open the rest as small popups. A row breaks where the window
  runs out, so a narrow window stacks what a wide one puts side by side.
- The window is for faces and lines: it is hidden while the New object or Sculpt tool is up and while only objects are
  selected. The Lines tool uses it for a line's pictures ("Pick..." below).
- The Item panel's "Textures" section keeps the picked face's two textures and, while the picture over a face is the
  target, the opacity controls.

**"Pick..." buttons.** Where a line has a picture to choose (a wall's Sides, Top and layers, the road's, verge's, ground's, sidewalk's and kerb's pictures, a ford's water) its
button "Pick..." arms the browser: the button lights, the browser says "Click a texture for the section's verge (Escape gives up)" (the line's verge and the section's are two buttons, each with its own target), and the next texture
clicked there goes to that picture and nothing else changes (the faces selected and the texture new faces get are left alone). Escape, the same button
again or another tool gives the picking up. A texture the stage's table lacks is added first, as for a face. The number field stays. When a section's verge has the same picture as its sidewalks' top, the panel says so (the verge then looks like a second sidewalk) and suggests another picture for the verge.

- **The picked face's textures** (in the Item panel). The picture of the face's texture (and of the second one over it, if it has one), with the
  texture's number in the stage's table, its picture and place on the sheet, its kind and its surfaces.
- **The grid.** A thumbnail of every texture of the game (each texture once, whatever stages have it) and of the pictures that
  the stages of the enabled mods bring. "Show" narrows it to everything, the favourites, a collection, this stage, a
  rally, a stage of the game or a mod; "Filter" takes words that must all be in a texture's name, its place of origin or its number; "Size"
  makes the thumbnails larger or smaller. Hovering a thumbnail names it and says where it comes from (the stages of the game
  that have it, or the mod and its stage). **A click puts the texture on the selected faces** as one step (undo deletes it
  again) and makes it the texture new faces get. A texture the stage's table does not have is added to the table first, as the
  [more than 256 textures](#more-than-256-textures) section says; a picture of another mod's stage is copied into this stage of a mod
  as a texture of its own, like the first selected face's (a mod in an archive cannot be copied from). With no faces selected a click only chooses the texture.
  A right click on a thumbnail has "Put on the selected faces" too.
  The thumbnails are made as the grid scrolls to them (a few every frame) and kept; opening the panel waits for none. The picked face's two textures ("Face's texture", "over it") show their pictures too, including the fade textures a mod's course builder makes (kinds 16000 and up, which the game's own info has no record for): the thumbnail is the fade's sheet mixed from the pictures it names, cut at the place the course's own info record gives.
- **None.** The "None" button in the rows above the grid takes the picture the list is put on (the face's own, or the one over it) off the selected faces, as one undo step. A face with no picture of its own shows only its picture over it, as the game's water faces do (the picked face's panel says "none" for such a texture, not that it is missing).
- **Where a picture comes from.** Under the picked face's texture the panel says where it comes from: in a stage, the stage's table; in a course a mod's program builds, the source stage and its picture number (for a texture of a fade the builder made, "made by the builder" and the pictures it fades).
- **The browser's own lists.** "Show" offers eight lists made from the game's textures. They cannot be changed; "Copy
  to a collection of mine" makes a collection of the player's from the one shown.

  | List | What is in it |
  | --- | --- |
  | Default: Water, Roads (tarmac), Gravel and dust, Grass, Verges | the textures by the surfaces the game's texture info gives them (the grass: every cell of the texture is grass or none) |
  | Shadows | the textures whose record draws them as shadows (byte `0x24` is 1): every shadow map, in all four shadow pictures |
  | Light (added) | the textures whose record adds their light (byte `0x24` is 2) |
  | Trees | the pictures the stages' tall tree walls are made of, trunks and foliage, found by looking at every stage's walls |

  A thumbnail of a shadow or a light texture has a small mark ("+light over", "darkens over", shortened on a small
  thumbnail). The tooltip and the picked face's texture line say "adds light when laid over", "darkens when laid over":
  the record's byte acts only when the texture is laid over another.
- **Favourites and collections.** The star at the top right of a thumbnail (it shows when the mouse is over it, and stays on a
  favourite) makes it a favourite. A collection is a named list of textures: type a name and press "Make collection", then
  right-click a thumbnail to add it to a collection or take it out (in "Show", a collection is a list of its own, with "Rename" and "Delete"
  under it). The favourites and the collections are kept in `var/rc2k_texture_sets.toml`: 64 collections at most, 4096
  textures in a list, a name of up to 40 characters, a file of up to 1 MB. A texture a list names that the
  game and the enabled mods no longer have (a mod deleted) stays in the list, shown red with the word "missing". A file the program
  cannot read is left as it is and said in the panel, with the reason, and nothing is written over it.

Wherever the editor names a stage of the game by its number (the browser's "This stage" and per-stage sources, the pickers' "in stage ...", the Rallies window, Stage details, messages), the stage's menu name follows the number: `21 Port Soderick`.

### The picture over a face's own

A drawn face may carry a second picture, laid over the first the way the first is laid and
showing by an opacity at each of the face's four corners (0 clear to 255 full; the connected rally's fades between two roads' pictures
are made so).

The browser's switch "A click puts a texture on" chooses which picture a click sets, as one step:

- **Face's picture** sets only the face's own (a picture over it stays);
- **Picture over it** sets only the second picture of the selected faces. It shows whole at once on a face that showed
  none: full opacity at its corners.

The Item panel's section shows the face's two pictures in two boxes side by side (a box is crossed when the face has
none there) and always offers the opacity, greyed with the reason on hover while the picked face has no picture over
its own:

| Control | Does |
| --- | --- |
| the line above the slider | says what the picked corners show now: one value, or *mixed* lowest..highest, counting only the faces with a picture over their own. The slider starts at it (the lowest when they differ) |
| the slider and **Set** | gives every picked corner (Tab picks corners; with faces selected, every corner of them) that opacity in the faces that use it |
| **Fade along the picked corners** | the opacity goes from 0 at the first corner picked to full (255) at the last, each picked corner taking how far along the way from the first to the last it stands (a corner beyond an end takes that end's) |
| **Delete picture over it** | takes the second picture and its opacities off the selected faces |

To fade over a stretch of road, pick a corner at its start first and one at its end last, or box the corners, then
press Fade along the picked corners.

- The opacity of the fourth corner shares its byte with the face's direction flags, so it can be a few below what is
  asked (249 at most).
- Each is one undo step.
- They are saved as `[[change]]` entries (`second_texture`, and `second_kind`, the face's own turn) and `[[opacity]]`
  entries of the [edit list](Stage-editor-stages#the-edit-list). In a course a mod's program builds they are made by
  the program's mode: the connected rally's join editor keeps them as entries of its document
  ([the join editor](Connected-join-editor#the-connected-rallys-join-editor)).

## Textures and surfaces

A face's **surface is the one its texture has** (the game keeps the surface kind with the texture, one per
cell of it, not with the face), so a surface is changed by putting a texture of that surface on the face:
select faces and click a texture in the browser. The scene shows the new texture at once; undo and
redo cover it. "Show a face with it" (in the rows above the grid) flies the camera to a face that uses the chosen texture. A face with a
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

**What changes in the stage.** Turning, flipping and laying along only change the corner order (the faces' looks).
Laying from above, repeating and shifting need a **texture of their own** for the faces: the same picture with another
mapping or window, made like a texture added from another stage (it is numbered from 256, after the stage's own) and
shared by every face given the same placement.

- A stage of a mod keeps it in its course (the extended format). The edit list of a stage of the game keeps it as a
  `[[texture]]` entry (the kind of the game's texture it shows and its info record in hexadecimal), in the same undo
  step as the faces' looks; the stage then loads in the extended course format (the Format line lists why).
- A texture holds its picture's coordinates in 8.8 pixels up to 255.99 pixels. So a 256 pixel picture can be zoomed
  into and moved inside but not repeated by Repeat x2 (that is what Lay from above is for), and the button says so; a
  smaller picture repeats up to 256 pixels (a 64 pixel place up to 3 times, a 128 pixel one twice).
- The table has room for 1024 textures: when it is full the button says so.
- A face whose picture is laid from the world does not turn or flip (the corners decide nothing): Lay along the longest
  edge puts it back to the corners' layout first.

**The texture's record.** A texture of its own may carry a **place**: four u16 (least u, least v, most u, most v, 8.8
pixels) at byte `0x30` of its 0x80-byte info record (always 0 in the game's own records, which repeat the whole page).
Every renderer wraps the texture coordinates of such a texture inside the place, holding them half a texel inside so
the filter never reads the neighbouring picture (the smaller mip levels still mix a little at the place's edge).

A record may also ask for the **mirrored repeat**: bit 0 of the u32 at byte `0x38` mirrors across (along u), bit 1 up
and down (along v), each alone or both (0 in the game's own records, a plain repeat). Every renderer follows it by
flipping each copy of the place against its neighbour on those axes. A picture mirrored on an axis moves by two places
along it where a plain one moves by one, so Shift and Repeat keep what is drawn.

The record travels as it is in the extended course's `TINF`, the edit list's `[[texture]]` and a mod program's entries.

**In a course a mod's program builds** (the connected rally's join editor) the Picture section makes *Texture of faces*
entries of the mode's document (with `order`, `second_order` and, for a picture laid another way, a `record`). A click
on a texture of the game's list that the course's table lacks makes a *Texture added to the course's table* entry: the
course built again carries them in its table past the first 256, and the texture is then chosen as on any stage (new
faces and walls get it). The mode must take texture edits (the join editor does); a mode that does not refuses the
section with that reason.

### Light shafts

The Item panel's **Face** section has a **Light shaft** button that makes the selected faces light shafts, like the
game's "god rays", in one undo step. Draw the face first (the New face tool, leaning, a few metres wide and tall), then
press the button. A face with no height and a triangle are refused.

What the button does to each face:

- the first picture is taken off;
- the picture over is the texture chosen in the browser if its record adds light, else the game's own (TX0736, added to
  the stage's table from a stage that has it if the table lacks it; the button says so when the game has no such
  texture). The browser's "Default: Light (added)" list shows the other textures that add light;
- the opacity goes from clear at the lowest corners to 153 of 255 at the highest;
- the face is not driven on (the switches are the game's);
- the picture is laid with its streaks along the face's height.

In a mod's mode that takes whole looks (host edit `LOOKS`, as the connected rally's join editor does) the shafts are
entries of the mode's document. A course whose table lacks the shaft texture gets it by the mode first, and the shafts
are made once the course is built again with it.

**The game's own.** The game's god rays (stage 22, Isle of Man 2, near Ballagyr: faces 40110, 40161, 40162 and 40229)
are leaning faces about 7 m wide and 15 m tall that have **no picture of their own**. Their second picture (the one
laid over) is TX0736's first cell, grey streaks whose texture record adds its light to what lies beneath (byte `0x24`
is 2: [Object and texture tables](Object-and-texture-tables)). The opacity at their corners fades from 0 at the foot to
about three fifths at the top; their type byte has bit 3 set and their switches are `0xC2` (not driven on).

### More than 256 textures

A face names its texture with a byte, so a stage has 256 textures. A stage of a mod may have up to 1024: a texture of the
browser that the stage's table lacks is added to it when it is clicked (the browser's "By number or file..." popup,
with "Add: stage", the texture's number and "Add to the stage", does the same for texture *n* of the game's stage *s*): its kind (which picture and
which part of it) is listed in this stage's table as the next texture past the last (256, 257 ...), unless the stage has that
kind already. The scene is made again at once with the new texture, which is put on the selected faces at once (or can be chosen later and put on faces or
used for new faces) (undo and redo cover it as any texture). The texture's **picture is loaded with the stage**: the stage's
picture lists get the picture the kind names (the extended course lists it), so a texture of any stage draws. A texture that animates
in its stage (water, say) is added with its animation and brings the textures it shows in turn (the ones the stage has already are
used as they are); its tint comes with it.

**Your own picture.** In a stage of a mod:

1. Choose a texture in the browser: the new one is to be like it (its surface).
2. Open "By number or file...".
3. Type the name of a PCX or PNG file in "Picture file" (a path, or a file inside the mod's folder), or pick it with
   the **Choose...** button under the box (the system's file picker).
4. Press "Add it as a texture".

The picture is made a PCX in the stage's folder (`stages/<name>/tx0902.pcx`, 0904 ... up to 0988:
[a stage's own pictures](Mod-stages#the-stages-own-pictures)), the texture is the whole picture, and it is listed as
the next texture.

- The picture is at most 256 x 256 pixels and its file at most 4 MB. A PNG is grey, colour or palette, of 8 bits, not
  interlaced, with no alpha.
- A stage has 44 pictures of its own at most (902, 904 ... 988): past them the editor says "the stage has all the
  pictures of its own it can have".
- The stage has to be saved in the mod first (a new stage is, as it is made). On a stage of the game the button is
  greyed: "only a stage of a mod can have pictures of its own: make a new stage first". With no texture chosen: "choose
  the texture in the list that the new one is to be like first".

### What is saved

Save writes the course in the game's own (plain) format whenever the stage fits it, and in the
[extended course format](Course-files#the-extended-course-format) only when something needs it, whatever format the
file had when it was opened. The **Format** line under the shelf's Save button says which now ("Original format", or
"Extended format: N reasons"). Open it for the reasons, each with what it is, how many faces or textures, a **Show it**
button (selects the faces and looks at them) and what to do to drop it.

What needs the extended format:

- faces using a texture numbered 256 or on (the table's kinds up to the highest used go with it, and the frames of the
  animations among them, with their pictures, records and tints), and lines naming such a texture;
- the carried textures' own traits: a place, a mirrored repeat, an info record of their own, a picture of the stage's
  own, an animation, a tint;
- the object slots and picture skins the stage sets;
- faces that carry **picture corners of their own**: a face a builder cut out of a tile, which shows its part of the
  tile's picture with no texture of its own for the cut. The reason says how many faces and *Show it* selects them.
  Deleting the corners (the editor has no button for it) shows the faces with their texture's whole picture again.

Textures added to the table but not used by any face are not kept in the original format. The edit list of a game
stage carries such a texture as a `[[texture]]` entry (a kind and a record), and the stage the game loads from it is in
the original format when none of the reasons holds. A list that names a texture the stage's table and its own entries
lack is refused when saved with that reason.

The game reads either format from a stage's `cdat00c`; a file of the extended format that is not whole is
refused with the reason (the mod is refused at start, as for any course that is not one the game can run).
